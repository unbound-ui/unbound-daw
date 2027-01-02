use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum CompLaneRating {
    #[default]
    Unrated,
    OneStar,
    TwoStar,
    ThreeStar,
    FourStar,
    FiveStar,
    FlaggedBest,
}

impl CompLaneRating {
    pub fn score(&self) -> u8 {
        match self {
            Self::Unrated => 0,
            Self::OneStar => 1,
            Self::TwoStar => 2,
            Self::ThreeStar => 3,
            Self::FourStar => 4,
            Self::FiveStar => 5,
            Self::FlaggedBest => 6,
        }
    }

    pub fn is_rated(&self) -> bool {
        !matches!(self, Self::Unrated)
    }

    pub fn from_stars(stars: u8) -> Result<Self, CompLaneSpecError> {
        match stars {
            0 => Ok(Self::Unrated),
            1 => Ok(Self::OneStar),
            2 => Ok(Self::TwoStar),
            3 => Ok(Self::ThreeStar),
            4 => Ok(Self::FourStar),
            5 => Ok(Self::FiveStar),
            6 => Ok(Self::FlaggedBest),
            other => Err(CompLaneSpecError::InvalidRatingScore { score: other }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AuditionSoloMode {
    Off,
    #[default]
    Exclusive,
    Additive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LanePromotionPolicy {
    #[default]
    PreserveSourceAsBackup,
    ReplaceMainInPlace,
    CopyRangeOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompLaneRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl CompLaneRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, CompLaneSpecError> {
        if end_tick <= start_tick {
            return Err(CompLaneSpecError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn contains_range(&self, inner: &Self) -> bool {
        self.start_tick <= inner.start_tick && inner.end_tick <= self.end_tick
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        self.start_tick <= tick && tick < self.end_tick
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompLaneEntry {
    pub lane_id: String,
    pub playlist_id: String,
    pub name: String,
    pub take_number: u32,
    pub range: CompLaneRange,
    pub rating: CompLaneRating,
    pub is_main: bool,
    pub is_locked: bool,
    pub is_muted: bool,
    pub is_audition_solo: bool,
    pub peak_dbfs_tenths: i32,
    pub tags: BTreeSet<String>,
}

impl CompLaneEntry {
    pub fn new(
        lane_id: String,
        playlist_id: String,
        name: String,
        take_number: u32,
        range: CompLaneRange,
        peak_dbfs_tenths: i32,
    ) -> Result<Self, CompLaneSpecError> {
        if lane_id.trim().is_empty() {
            return Err(CompLaneSpecError::EmptyIdentifier {
                field: "备选轨标识".to_string(),
            });
        }
        if playlist_id.trim().is_empty() {
            return Err(CompLaneSpecError::EmptyIdentifier {
                field: "播放列表标识".to_string(),
            });
        }
        if name.trim().is_empty() {
            return Err(CompLaneSpecError::EmptyIdentifier {
                field: "备选轨名称".to_string(),
            });
        }
        if take_number == 0 {
            return Err(CompLaneSpecError::InvalidTakeNumber { take_number });
        }
        Ok(Self {
            lane_id,
            playlist_id,
            name,
            take_number,
            range,
            rating: CompLaneRating::Unrated,
            is_main: false,
            is_locked: false,
            is_muted: false,
            is_audition_solo: false,
            peak_dbfs_tenths,
            tags: BTreeSet::new(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotionRecord {
    pub record_id: u64,
    pub source_lane_id: String,
    pub previous_main_lane_id: String,
    pub policy: LanePromotionPolicy,
    pub promoted_range: CompLaneRange,
    pub timestamp_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompLaneBoardSummary {
    pub total_lanes: usize,
    pub rated_lanes: usize,
    pub unrated_lanes: usize,
    pub active_solo_count: usize,
    pub locked_lanes: usize,
    pub highest_rating_score: u8,
    pub main_lane_id: Option<String>,
    pub promotion_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompLaneSpecError {
    EmptyIdentifier {
        field: String,
    },
    InvalidRatingScore {
        score: u8,
    },
    InvalidTakeNumber {
        take_number: u32,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    DuplicateLaneId {
        lane_id: String,
    },
    LaneNotFound {
        lane_id: String,
    },
    LaneLocked {
        lane_id: String,
    },
    MainLaneAlreadySelected {
        lane_id: String,
    },
    MainLaneMissing,
    CannotRemoveMainLane {
        lane_id: String,
    },
    AuditionSoloDisabled,
    PromotionRangeOutOfBounds {
        lane_id: String,
        requested_start: u64,
        requested_end: u64,
    },
    PromotionHistoryEmpty,
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for CompLaneSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段「{field}」不能为空"),
            Self::InvalidRatingScore { score } => {
                write!(f, "无效的评分等级数值：{score}，允许范围为 0 到 6")
            }
            Self::InvalidTakeNumber { take_number } => {
                write!(f, "无效的录音条次编号：{take_number}，必须大于 0")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "无效的时间区间：起点 {start_tick} 必须小于终点 {end_tick}"
            ),
            Self::DuplicateLaneId { lane_id } => {
                write!(f, "备选轨标识重复：{lane_id}")
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到指定的备选轨：{lane_id}")
            }
            Self::LaneLocked { lane_id } => {
                write!(f, "备选轨已锁定，无法执行修改或提升操作：{lane_id}")
            }
            Self::MainLaneAlreadySelected { lane_id } => {
                write!(f, "备选轨当前已是主轨，无需重复提升：{lane_id}")
            }
            Self::MainLaneMissing => write!(f, "当前轨道尚未设置主轨"),
            Self::CannotRemoveMainLane { lane_id } => {
                write!(f, "无法移除当前主轨：{lane_id}，请先提升其他备选轨")
            }
            Self::AuditionSoloDisabled => write!(f, "当前试听独奏模式已关闭"),
            Self::PromotionRangeOutOfBounds {
                lane_id,
                requested_start,
                requested_end,
            } => write!(
                f,
                "备选轨 {lane_id} 的提升区间 [{requested_start}, {requested_end}) 超出源区间范围"
            ),
            Self::PromotionHistoryEmpty => write!(f, "没有可回滚的主轨提升记录"),
            Self::InvariantViolation { detail } => {
                write!(f, "多播放列表状态不变量校验失败：{detail}")
            }
        }
    }
}

impl Error for CompLaneSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPlaylistCompSpec {
    pub track_id: String,
    pub track_name: String,
    pub main_lane_id: Option<String>,
    pub lanes: BTreeMap<String, CompLaneEntry>,
    pub solo_mode: AuditionSoloMode,
    pub active_solo_ids: BTreeSet<String>,
    pub max_clipping_dbfs_tenths: i32,
    pub promotion_history: Vec<PromotionRecord>,
    next_record_id: u64,
}

impl TrackPlaylistCompSpec {
    pub fn new(track_id: String, track_name: String) -> Result<Self, CompLaneSpecError> {
        if track_id.trim().is_empty() {
            return Err(CompLaneSpecError::EmptyIdentifier {
                field: "轨道标识".to_string(),
            });
        }
        if track_name.trim().is_empty() {
            return Err(CompLaneSpecError::EmptyIdentifier {
                field: "轨道名称".to_string(),
            });
        }
        Ok(Self {
            track_id,
            track_name,
            main_lane_id: None,
            lanes: BTreeMap::new(),
            solo_mode: AuditionSoloMode::Exclusive,
            active_solo_ids: BTreeSet::new(),
            max_clipping_dbfs_tenths: 0,
            promotion_history: Vec::new(),
            next_record_id: 1,
        })
    }

    pub fn register_lane(&mut self, mut entry: CompLaneEntry) -> Result<(), CompLaneSpecError> {
        if self.lanes.contains_key(&entry.lane_id) {
            return Err(CompLaneSpecError::DuplicateLaneId {
                lane_id: entry.lane_id,
            });
        }
        let lane_id = entry.lane_id.clone();
        if self.main_lane_id.is_none() || entry.is_main {
            if let Some(prev_id) = self.main_lane_id.clone() {
                if let Some(prev) = self.lanes.get_mut(&prev_id) {
                    prev.is_main = false;
                }
            }
            entry.is_main = true;
            self.main_lane_id = Some(lane_id.clone());
        }
        if entry.is_audition_solo {
            match self.solo_mode {
                AuditionSoloMode::Off => {
                    entry.is_audition_solo = false;
                }
                AuditionSoloMode::Exclusive => {
                    self.clear_all_audition_solo();
                    entry.is_muted = false;
                    self.active_solo_ids.insert(lane_id.clone());
                }
                AuditionSoloMode::Additive => {
                    entry.is_muted = false;
                    self.active_solo_ids.insert(lane_id.clone());
                }
            }
        }
        self.lanes.insert(lane_id, entry);
        Ok(())
    }

    pub fn remove_lane(&mut self, lane_id: &str) -> Result<CompLaneEntry, CompLaneSpecError> {
        let (is_main, is_locked) = match self.lanes.get(lane_id) {
            Some(entry) => (entry.is_main, entry.is_locked),
            None => {
                return Err(CompLaneSpecError::LaneNotFound {
                    lane_id: lane_id.to_string(),
                });
            }
        };
        if is_main {
            return Err(CompLaneSpecError::CannotRemoveMainLane {
                lane_id: lane_id.to_string(),
            });
        }
        if is_locked {
            return Err(CompLaneSpecError::LaneLocked {
                lane_id: lane_id.to_string(),
            });
        }
        self.active_solo_ids.remove(lane_id);
        match self.lanes.remove(lane_id) {
            Some(entry) => Ok(entry),
            None => Err(CompLaneSpecError::LaneNotFound {
                lane_id: lane_id.to_string(),
            }),
        }
    }

    pub fn set_rating(
        &mut self,
        lane_id: &str,
        rating: CompLaneRating,
    ) -> Result<(), CompLaneSpecError> {
        let entry = self.get_lane_mut(lane_id)?;
        if entry.is_locked {
            return Err(CompLaneSpecError::LaneLocked {
                lane_id: lane_id.to_string(),
            });
        }
        entry.rating = rating;
        Ok(())
    }

    pub fn set_lane_locked(
        &mut self,
        lane_id: &str,
        locked: bool,
    ) -> Result<(), CompLaneSpecError> {
        let entry = self.get_lane_mut(lane_id)?;
        entry.is_locked = locked;
        Ok(())
    }

    pub fn set_lane_muted(&mut self, lane_id: &str, muted: bool) -> Result<(), CompLaneSpecError> {
        let entry = self.get_lane_mut(lane_id)?;
        if entry.is_locked {
            return Err(CompLaneSpecError::LaneLocked {
                lane_id: lane_id.to_string(),
            });
        }
        entry.is_muted = muted;
        if muted && entry.is_audition_solo {
            entry.is_audition_solo = false;
            self.active_solo_ids.remove(lane_id);
        }
        Ok(())
    }

    pub fn set_solo_mode(&mut self, mode: AuditionSoloMode) {
        self.solo_mode = mode;
        match mode {
            AuditionSoloMode::Off => {
                self.clear_all_audition_solo();
            }
            AuditionSoloMode::Exclusive => {
                if self.active_solo_ids.len() > 1 {
                    let keep = self.active_solo_ids.iter().next().cloned();
                    self.clear_all_audition_solo();
                    if let Some(id) = keep {
                        if let Some(entry) = self.lanes.get_mut(&id) {
                            entry.is_audition_solo = true;
                            self.active_solo_ids.insert(id);
                        }
                    }
                }
            }
            AuditionSoloMode::Additive => {}
        }
    }

    pub fn toggle_audition_solo(
        &mut self,
        lane_id: &str,
        enabled: bool,
    ) -> Result<Vec<String>, CompLaneSpecError> {
        if !self.lanes.contains_key(lane_id) {
            return Err(CompLaneSpecError::LaneNotFound {
                lane_id: lane_id.to_string(),
            });
        }
        if enabled && self.solo_mode == AuditionSoloMode::Off {
            return Err(CompLaneSpecError::AuditionSoloDisabled);
        }
        if enabled {
            if self.solo_mode == AuditionSoloMode::Exclusive {
                self.clear_all_audition_solo();
            }
            if let Some(entry) = self.lanes.get_mut(lane_id) {
                entry.is_audition_solo = true;
                entry.is_muted = false;
            }
            self.active_solo_ids.insert(lane_id.to_string());
        } else {
            if let Some(entry) = self.lanes.get_mut(lane_id) {
                entry.is_audition_solo = false;
            }
            self.active_solo_ids.remove(lane_id);
        }
        Ok(self.active_solo_ids.iter().cloned().collect())
    }

    pub fn clear_all_audition_solo(&mut self) {
        let ids: Vec<String> = self.active_solo_ids.iter().cloned().collect();
        for id in ids {
            if let Some(entry) = self.lanes.get_mut(&id) {
                entry.is_audition_solo = false;
            }
        }
        self.active_solo_ids.clear();
    }

    pub fn effective_audition_lanes(&self) -> Vec<&CompLaneEntry> {
        if !self.active_solo_ids.is_empty() {
            let mut result = Vec::new();
            for id in &self.active_solo_ids {
                if let Some(entry) = self.lanes.get(id) {
                    result.push(entry);
                }
            }
            return result;
        }
        if let Some(main_id) = &self.main_lane_id {
            if let Some(entry) = self.lanes.get(main_id) {
                if !entry.is_muted {
                    return vec![entry];
                }
            }
        }
        Vec::new()
    }

    pub fn add_tag(&mut self, lane_id: &str, tag: String) -> Result<(), CompLaneSpecError> {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            return Err(CompLaneSpecError::EmptyIdentifier {
                field: "标签内容".to_string(),
            });
        }
        let entry = self.get_lane_mut(lane_id)?;
        if entry.is_locked {
            return Err(CompLaneSpecError::LaneLocked {
                lane_id: lane_id.to_string(),
            });
        }
        entry.tags.insert(trimmed.to_string());
        Ok(())
    }

    pub fn remove_tag(&mut self, lane_id: &str, tag: &str) -> Result<bool, CompLaneSpecError> {
        let entry = self.get_lane_mut(lane_id)?;
        if entry.is_locked {
            return Err(CompLaneSpecError::LaneLocked {
                lane_id: lane_id.to_string(),
            });
        }
        Ok(entry.tags.remove(tag.trim()))
    }

    pub fn lanes_with_min_rating(&self, min_rating: CompLaneRating) -> Vec<&CompLaneEntry> {
        let threshold = min_rating.score();
        let mut items: Vec<&CompLaneEntry> = self
            .lanes
            .values()
            .filter(|entry| entry.rating.score() >= threshold)
            .collect();
        items.sort_by(|a, b| {
            b.rating
                .score()
                .cmp(&a.rating.score())
                .then_with(|| b.take_number.cmp(&a.take_number))
                .then_with(|| a.lane_id.cmp(&b.lane_id))
        });
        items
    }

    pub fn best_candidate_lane(&self, range: &CompLaneRange) -> Option<&CompLaneEntry> {
        let mut best: Option<&CompLaneEntry> = None;
        for entry in self.lanes.values() {
            if entry.is_muted || !entry.range.overlaps(range) {
                continue;
            }
            if entry.peak_dbfs_tenths > self.max_clipping_dbfs_tenths {
                continue;
            }
            match best {
                None => best = Some(entry),
                Some(current) => {
                    let entry_key = (
                        entry.rating.score(),
                        entry.range.contains_range(range),
                        entry.take_number,
                    );
                    let current_key = (
                        current.rating.score(),
                        current.range.contains_range(range),
                        current.take_number,
                    );
                    if entry_key > current_key
                        || (entry_key == current_key && entry.lane_id < current.lane_id)
                    {
                        best = Some(entry);
                    }
                }
            }
        }
        best
    }

    pub fn promote_to_main(
        &mut self,
        lane_id: &str,
        policy: LanePromotionPolicy,
        target_range: Option<CompLaneRange>,
        timestamp_tick: u64,
    ) -> Result<PromotionRecord, CompLaneSpecError> {
        let prev_main_id = match self.main_lane_id.clone() {
            Some(id) => id,
            None => return Err(CompLaneSpecError::MainLaneMissing),
        };
        if prev_main_id == lane_id {
            return Err(CompLaneSpecError::MainLaneAlreadySelected {
                lane_id: lane_id.to_string(),
            });
        }
        let (source_range, source_locked) = match self.lanes.get(lane_id) {
            Some(entry) => (entry.range, entry.is_locked),
            None => {
                return Err(CompLaneSpecError::LaneNotFound {
                    lane_id: lane_id.to_string(),
                });
            }
        };
        let prev_locked = match self.lanes.get(&prev_main_id) {
            Some(entry) => entry.is_locked,
            None => return Err(CompLaneSpecError::MainLaneMissing),
        };
        if source_locked {
            return Err(CompLaneSpecError::LaneLocked {
                lane_id: lane_id.to_string(),
            });
        }
        if prev_locked {
            return Err(CompLaneSpecError::LaneLocked {
                lane_id: prev_main_id,
            });
        }
        let promoted_range = match target_range {
            Some(r) => {
                if !source_range.contains_range(&r) {
                    return Err(CompLaneSpecError::PromotionRangeOutOfBounds {
                        lane_id: lane_id.to_string(),
                        requested_start: r.start_tick,
                        requested_end: r.end_tick,
                    });
                }
                r
            }
            None => source_range,
        };
        if let Some(prev) = self.lanes.get_mut(&prev_main_id) {
            prev.is_main = false;
            if policy == LanePromotionPolicy::ReplaceMainInPlace {
                prev.is_muted = true;
            }
        }
        if let Some(next_main) = self.lanes.get_mut(lane_id) {
            next_main.is_main = true;
            next_main.is_muted = false;
            next_main.is_audition_solo = false;
        }
        self.active_solo_ids.remove(lane_id);
        self.main_lane_id = Some(lane_id.to_string());
        let record_id = self.next_record_id;
        self.next_record_id = self.next_record_id.saturating_add(1);
        let record = PromotionRecord {
            record_id,
            source_lane_id: lane_id.to_string(),
            previous_main_lane_id: prev_main_id,
            policy,
            promoted_range,
            timestamp_tick,
        };
        self.promotion_history.push(record.clone());
        Ok(record)
    }

    pub fn rollback_last_promotion(&mut self) -> Result<PromotionRecord, CompLaneSpecError> {
        let last = match self.promotion_history.pop() {
            Some(record) => record,
            None => return Err(CompLaneSpecError::PromotionHistoryEmpty),
        };
        if let Some(current_main) = self.lanes.get_mut(&last.source_lane_id) {
            current_main.is_main = false;
        }
        if let Some(previous_main) = self.lanes.get_mut(&last.previous_main_lane_id) {
            previous_main.is_main = true;
            previous_main.is_muted = false;
        }
        self.main_lane_id = Some(last.previous_main_lane_id.clone());
        Ok(last)
    }

    pub fn validate_invariants(&self) -> Result<(), CompLaneSpecError> {
        let mut main_ids = Vec::new();
        let mut solo_flags = BTreeSet::new();
        for (key, entry) in &self.lanes {
            if key != &entry.lane_id {
                return Err(CompLaneSpecError::InvariantViolation {
                    detail: format!("映射键 {key} 与备选轨标识 {} 不一致", entry.lane_id),
                });
            }
            if entry.range.end_tick <= entry.range.start_tick {
                return Err(CompLaneSpecError::InvariantViolation {
                    detail: format!("备选轨 {} 时间区间非法", entry.lane_id),
                });
            }
            if entry.is_main {
                main_ids.push(entry.lane_id.clone());
            }
            if entry.is_audition_solo {
                solo_flags.insert(entry.lane_id.clone());
            }
        }
        if main_ids.len() > 1 {
            return Err(CompLaneSpecError::InvariantViolation {
                detail: "存在多条被标记为主轨的备选轨".to_string(),
            });
        }
        match (&self.main_lane_id, main_ids.first()) {
            (Some(declared), Some(actual)) if declared == actual => {}
            (None, None) => {}
            _ => {
                return Err(CompLaneSpecError::InvariantViolation {
                    detail: "主轨引用指针与备选轨状态标记不一致".to_string(),
                });
            }
        }
        if solo_flags != self.active_solo_ids {
            return Err(CompLaneSpecError::InvariantViolation {
                detail: "试听独奏集合与备选轨独奏标记不一致".to_string(),
            });
        }
        if self.solo_mode == AuditionSoloMode::Off && !self.active_solo_ids.is_empty() {
            return Err(CompLaneSpecError::InvariantViolation {
                detail: "试听独奏已关闭但仍存在激活的独奏备选轨".to_string(),
            });
        }
        if self.solo_mode == AuditionSoloMode::Exclusive && self.active_solo_ids.len() > 1 {
            return Err(CompLaneSpecError::InvariantViolation {
                detail: "排他试听模式下不允许同时独奏多条备选轨".to_string(),
            });
        }
        Ok(())
    }

    pub fn build_summary(&self) -> CompLaneBoardSummary {
        let total_lanes = self.lanes.len();
        let mut rated_lanes = 0usize;
        let mut locked_lanes = 0usize;
        let mut highest_rating_score = 0u8;
        for entry in self.lanes.values() {
            if entry.rating.is_rated() {
                rated_lanes = rated_lanes.saturating_add(1);
            }
            if entry.is_locked {
                locked_lanes = locked_lanes.saturating_add(1);
            }
            let score = entry.rating.score();
            if score > highest_rating_score {
                highest_rating_score = score;
            }
        }
        CompLaneBoardSummary {
            total_lanes,
            rated_lanes,
            unrated_lanes: total_lanes.saturating_sub(rated_lanes),
            active_solo_count: self.active_solo_ids.len(),
            locked_lanes,
            highest_rating_score,
            main_lane_id: self.main_lane_id.clone(),
            promotion_count: self.promotion_history.len(),
        }
    }

    fn get_lane_mut(&mut self, lane_id: &str) -> Result<&mut CompLaneEntry, CompLaneSpecError> {
        match self.lanes.get_mut(lane_id) {
            Some(entry) => Ok(entry),
            None => Err(CompLaneSpecError::LaneNotFound {
                lane_id: lane_id.to_string(),
            }),
        }
    }
}

#[cfg(test)]
mod tests;
